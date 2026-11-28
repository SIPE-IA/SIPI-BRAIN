mod common;
use common::{ORIGIN, TestClient};
use serde_json::json;

const CATALOG: &str = "/api/admin/connection-destinations";
const CONNECTION: &str = "/api/admin/agents/insight/connection";
const VERIFY: &str = "/api/admin/agents/insight/connection/test";

#[tokio::test]
async fn default_catalog_denies_unapproved_configuration_and_has_no_side_effects() {
    let mut c = TestClient::knowledge().await;
    assert_eq!(c.get(CATALOG).await.status, 403);
    assert_eq!(
        c.request("PUT", CONNECTION, json!({}), Some(ORIGIN), true)
            .await
            .status,
        403
    );
    assert_eq!(c.post(VERIFY, json!({"revision":"none"})).await.status, 403);
    c.login("admin").await;
    assert_eq!(c.get(CATALOG).await.body, json!({"items":[]}));
    let before = c.business_snapshot().await;
    let config = json!({"destination_id":"unapproved","expected_identity":"insight"});
    assert_eq!(
        c.request("PUT", CONNECTION, config.clone(), Some(ORIGIN), false)
            .await
            .body["code"],
        "invalid_request_origin"
    );
    assert_eq!(
        c.request("PUT", CONNECTION, config, Some(ORIGIN), true)
            .await
            .status,
        400
    );
    assert_eq!(
        c.post(VERIFY, json!({"revision":"none"})).await.body,
        json!({"status":"not_testable","revision":"none"})
    );
    assert_eq!(c.business_snapshot().await, before);
}

#[cfg(feature = "local-connection-fixture")]
mod fixture {
    use super::*;
    use serde_json::{Value, json};
    use sipibrain::{agent_connection::Catalog, api::application_with_catalog};
    use std::{path::Path, time::Duration};
    use tokio::{io::AsyncWriteExt, net::TcpListener, time::timeout};

    fn publish(path: &Path, version: u64, entries: &[Value]) {
        let tmp = path.with_extension("tmp");
        std::fs::write(
            &tmp,
            json!({"version": version, "destinations": entries}).to_string(),
        )
        .unwrap();
        std::fs::rename(tmp, path).unwrap();
    }

    async fn save(c: &mut TestClient, identity: &str) -> Value {
        let response = c
            .request(
                "PUT",
                CONNECTION,
                json!({
                    "destination_id":"fixture","expected_identity":identity
                }),
                Some(ORIGIN),
                true,
            )
            .await;
        assert_eq!(response.status, 200);
        response.body
    }

    #[tokio::test]
    async fn verification_preserves_business_data_and_fails_closed_on_revocation() {
        let mut c = TestClient::knowledge().await;
        c.login("admin").await;
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let path = c.root.join("catalog.json");
        let entry = json!({"id":"fixture","label":"Fixture","port":listener.local_addr().unwrap().port(),"version":"a"});
        publish(&path, 1, std::slice::from_ref(&entry));
        let catalog = Catalog::fixture(path.clone());
        c.router = application_with_catalog(c.pool.clone(), ORIGIN, &c.root, catalog.clone())
            .await
            .unwrap();
        assert_eq!(
            c.get(CATALOG).await.body,
            json!({"items":[{"id":"fixture","label":"Fixture","port":listener.local_addr().unwrap().port()}]})
        );
        let first = save(&mut c, "first").await;
        assert_eq!(save(&mut c, "first").await, first);
        let saved = save(&mut c, "expected").await;
        assert_ne!(saved["revision"], first["revision"]);
        let before = c.business_snapshot().await;
        assert_eq!(
            c.get("/api/admin/agents").await.body["items"]
                .as_array()
                .unwrap()
                .iter()
                .find(|item| item["id"] == "insight")
                .unwrap()["connection"],
            saved
        );
        let test = json!({"revision":saved["revision"]});

        for (identity, outcome) in [
            ("expected", "verified"),
            ("wrong", "identity_unverified"),
            ("", "unreachable"),
        ] {
            let respond = async {
                let (mut socket, _) = timeout(Duration::from_secs(3), listener.accept())
                    .await
                    .unwrap()
                    .unwrap();
                if identity.is_empty() {
                    tokio::time::sleep(Duration::from_millis(9200)).await;
                } else {
                    socket
                        .write_all(serde_json::to_string(identity).unwrap().as_bytes())
                        .await
                        .unwrap();
                    socket.shutdown().await.unwrap();
                }
            };
            let (reply, _) = tokio::join!(c.post(VERIFY, test.clone()), respond);
            assert_eq!(reply.status, 200);
            assert_eq!(
                reply.body,
                json!({"status":outcome,"revision":saved["revision"]})
            );
            assert_eq!(c.business_snapshot().await, before);
        }

        let redirected_to = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let redirect = async {
            let (mut socket, _) = listener.accept().await.unwrap();
            socket
                .write_all(
                    json!({"redirect":redirected_to.local_addr().unwrap().to_string()})
                        .to_string()
                        .as_bytes(),
                )
                .await
                .unwrap();
            socket.shutdown().await.unwrap();
        };
        let (reply, _) = tokio::join!(
            c.post(VERIFY, test.clone()),
            timeout(Duration::from_secs(3), redirect)
        );
        assert_eq!(reply.body["status"], "not_testable");
        assert!(
            timeout(Duration::from_millis(40), redirected_to.accept())
                .await
                .is_err()
        );

        for (revoked, reapproved) in [(2, None), (4, Some(5))] {
            let revoke_while_waiting = async {
                let (mut socket, _) = timeout(Duration::from_secs(3), listener.accept())
                    .await
                    .unwrap()
                    .unwrap();
                publish(&path, revoked, &[]);
                catalog.destinations().await;
                if let Some(version) = reapproved {
                    let mut new = entry.clone();
                    new["version"] = json!("b");
                    publish(&path, version, &[new]);
                    catalog.destinations().await;
                }
                socket.write_all(br#""expected""#).await.unwrap();
                socket.shutdown().await.unwrap();
            };
            let (reply, _) = tokio::join!(c.post(VERIFY, test.clone()), revoke_while_waiting);
            assert_eq!(reply.status, 200);
            assert_eq!(
                reply.body,
                json!({"status":"not_testable","revision":saved["revision"]})
            );
            if reapproved.is_none() {
                assert_eq!(c.get(CATALOG).await.body, json!({"items":[]}));
                let rejected = c
                    .request(
                        "PUT",
                        CONNECTION,
                        json!({"destination_id":"fixture","expected_identity":"new"}),
                        Some(ORIGIN),
                        true,
                    )
                    .await;
                assert_eq!(rejected.status, 400);
                assert_eq!(
                    c.post(VERIFY, test.clone()).await.body["status"],
                    "not_testable"
                );
                assert!(
                    timeout(Duration::from_millis(40), listener.accept())
                        .await
                        .is_err()
                );
                let mut new = entry.clone();
                new["version"] = json!("b");
                publish(&path, 3, &[new]);
            }
        }
        let gate = catalog.lock().await;
        let mut queued = Box::pin(c.post(VERIFY, test.clone()));
        assert!(
            std::future::poll_fn(|cx| {
                std::task::Poll::Ready(std::future::Future::poll(queued.as_mut(), cx).is_pending())
            })
            .await
        );
        publish(&path, 6, &[]);
        drop(gate);
        assert_eq!(queued.await.body["status"], "not_testable");
        assert!(
            timeout(Duration::from_millis(40), listener.accept())
                .await
                .is_err()
        );
        assert_eq!(c.business_snapshot().await, before);
    }

    #[tokio::test]
    async fn approved_port_update_routes_only_to_the_active_listener() {
        let mut c = TestClient::knowledge().await;
        c.login("admin").await;
        let a = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let b = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (port_a, port_b) = (
            a.local_addr().unwrap().port(),
            b.local_addr().unwrap().port(),
        );
        let entry = |port, version| json!({"id":"fixture","label":"SIPI Insight","port":port,"version":version});
        let a_entry = entry(port_a, "a");
        let b_entry = entry(port_b, "b");
        let path = c.root.join("port-catalog.json");
        publish(&path, 1, std::slice::from_ref(&a_entry));
        let catalog = Catalog::fixture(path.clone());
        c.router = application_with_catalog(c.pool.clone(), ORIGIN, &c.root, catalog.clone())
            .await
            .unwrap();
        let reply = |port| json!({"items":[{"id":"fixture","label":"SIPI Insight","port":port}]});
        assert_eq!(c.get(CATALOG).await.body, reply(port_a));
        let saved = save(&mut c, "expected").await;
        let request = json!({"revision":saved["revision"]});
        let before = c.business_snapshot().await;

        let (old_ok, _) = tokio::join!(
            c.post(VERIFY, request.clone()),
            return_identity(&a, b"\"expected\"")
        );
        assert_eq!(old_ok.body["status"], "verified");

        publish(
            &path.with_extension("pending.json"),
            2,
            std::slice::from_ref(&b_entry),
        );
        assert_eq!(c.get(CATALOG).await.body, reply(port_a));
        no_contact(&b).await;
        publish(&path, 2, &[entry(port_b, "")]);
        assert_eq!(c.get(CATALOG).await.body, json!({"items":[]}));
        assert_eq!(
            c.post(VERIFY, request.clone()).await.body["status"],
            "not_testable"
        );
        no_contact(&a).await;
        no_contact(&b).await;

        publish(&path, 1, std::slice::from_ref(&a_entry));
        let replace_during_response = async {
            let mut socket = accepted(&a).await;
            publish(&path, 3, std::slice::from_ref(&b_entry));
            assert_eq!(catalog.destinations().await.items.len(), 1);
            socket.write_all(br#""expected""#).await.unwrap();
            socket.shutdown().await.unwrap();
        };
        let (stale, _) = tokio::join!(c.post(VERIFY, request.clone()), replace_during_response);
        assert_eq!(stale.body["status"], "not_testable");
        assert_eq!(c.get(CATALOG).await.body, reply(port_b));

        let injected = c
            .request(
                "PUT",
                CONNECTION,
                json!({"destination_id":"fixture","expected_identity":"expected","port":port_a}),
                Some(ORIGIN),
                true,
            )
            .await;
        assert_eq!(injected.body["code"], "invalid_input");
        assert_eq!(
            c.post(VERIFY, json!({"revision":saved["revision"],"port":port_a}))
                .await
                .body["code"],
            "invalid_input"
        );
        no_contact(&a).await;
        no_contact(&b).await;

        for (body, outcome) in [
            (b"\"expected\"".as_slice(), "verified"),
            (b"\"different\"".as_slice(), "identity_unverified"),
        ] {
            let (current, _) =
                tokio::join!(c.post(VERIFY, request.clone()), return_identity(&b, body));
            assert_eq!(
                current.body,
                json!({"status":outcome,"revision":saved["revision"]})
            );
        }
        no_contact(&a).await;

        let round_trip = async {
            let mut socket = accepted(&b).await;
            publish(&path, 4, std::slice::from_ref(&a_entry));
            catalog.destinations().await;
            publish(&path, 5, std::slice::from_ref(&b_entry));
            catalog.destinations().await;
            socket.write_all(br#""expected""#).await.unwrap();
            socket.shutdown().await.unwrap();
        };
        let (stale, _) = tokio::join!(c.post(VERIFY, request.clone()), round_trip);
        assert_eq!(stale.body["status"], "not_testable");

        publish(&path, 6, std::slice::from_ref(&a_entry));
        assert_eq!(c.get(CATALOG).await.body, reply(port_a));
        let gate = catalog.lock().await;
        let mut queued = Box::pin(c.post(VERIFY, request));
        assert!(
            std::future::poll_fn(|cx| std::task::Poll::Ready(
                std::future::Future::poll(queued.as_mut(), cx).is_pending()
            ))
            .await
        );
        // The queued request cannot bind to A before it acquires the same gate as activation.
        publish(&path, 7, std::slice::from_ref(&b_entry));
        drop(gate);
        let (current, _) = tokio::join!(queued, return_identity(&b, br#""expected""#));
        assert_eq!(
            current.body,
            json!({"status":"verified","revision":saved["revision"]})
        );
        no_contact(&a).await;
        no_contact(&b).await;
        assert_eq!(c.business_snapshot().await, before);
        println!(
            "Port A={port_a}, port B={port_b}; versions 1/A, rejected 2, 3/B, 4/A, 5/B, 6/A, 7/B; zero stale contacts."
        );
    }

    async fn accepted(listener: &TcpListener) -> tokio::net::TcpStream {
        timeout(Duration::from_secs(3), listener.accept())
            .await
            .unwrap()
            .unwrap()
            .0
    }

    async fn return_identity(listener: &TcpListener, body: &[u8]) {
        let mut socket = accepted(listener).await;
        socket.write_all(body).await.unwrap();
        socket.shutdown().await.unwrap();
    }

    async fn no_contact(listener: &TcpListener) {
        assert!(
            timeout(Duration::from_millis(40), listener.accept())
                .await
                .is_err()
        );
    }
}

#[test]
fn loopback_mtls_requires_local_absolute_configuration_paths() {
    use sipibrain::agent_connection::Catalog;
    let path = std::path::PathBuf::from("relative-mtls.json");
    assert!(Catalog::local_mtls(&path).is_err());
}
