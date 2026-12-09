ALTER TABLE exchange_receipts ADD COLUMN delivered_refs TEXT NOT NULL DEFAULT '[]'
    CHECK (CASE WHEN json_valid(delivered_refs) THEN json_type(delivered_refs) = 'array'
                AND (state = 'transferred' OR json_array_length(delivered_refs) = 0)
           ELSE 0 END);
