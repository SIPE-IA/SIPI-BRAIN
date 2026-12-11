"""Registers one CLI agent inside the nexus container and prints its credential once.

Usage: python /tools/register_agent.py <agent_id>
       python /tools/register_agent.py <agent_id> --revoke
"""

import hashlib
import secrets
import sys

from nexus_registry import Registry

agent_id = sys.argv[1]
if sys.argv[2:] == ["--revoke"]:
    if not Registry().revoke_agent(agent_id):
        sys.exit(f"unknown agent: {agent_id}")
    print(f"revoked: {agent_id}")
else:
    credential = secrets.token_urlsafe(32)
    Registry().add_agent(
        {
            "agent_id": agent_id,
            "name": agent_id,
            "connection_type": "cli",
            "role_id": "role-agent",
            "secret_sha256": hashlib.sha256(credential.encode()).hexdigest(),
        }
    )
    print(credential)
