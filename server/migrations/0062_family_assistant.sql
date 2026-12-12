-- A family tunes its own assistant (#154, docs/protocol.md, "The family's own
-- assistant").
--
-- 1. The owner's instructions: one sealed text per family, added to the
--    system prompt after the server's own. NULL is "none", which is what
--    every family had before and what the assistant then does.
-- 2. Facts the family wants the assistant to know, one row each, and the
--    two settings that govern them: whether they are sent at all (off by
--    default — it is new outbound data) and who may add them.
--
-- Everything a person wrote is sealed under the FAMILY's key (#59), the
-- embedding included: an embedding of a short text can be turned back into
-- most of that text, so a plain vector column would hand the facts to
-- whoever has the database without the key file, and would outlive the
-- family's deletion in every backup. Facts are therefore ranked in the
-- server, not in PostgreSQL, and this needs no extension.

ALTER TABLE families
    ADD COLUMN ai_instructions BYTEA
        CONSTRAINT families_ai_instructions_sealed
            CHECK (substr(ai_instructions, 1, 1) = '\x01'::bytea),
    ADD COLUMN ai_facts BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN ai_facts_editors TEXT NOT NULL DEFAULT 'owner'
        CONSTRAINT families_ai_facts_editors_known
            CHECK (ai_facts_editors IN ('owner', 'members'));

CREATE TABLE assistant_facts (
    id              BIGSERIAL   PRIMARY KEY,
    -- A family's facts go with the family.
    family_id       BIGINT      NOT NULL REFERENCES families(id) ON DELETE CASCADE,
    -- Who wrote it. An account is tombstoned rather than deleted, so
    -- deleting one removes its facts explicitly (`scrub_account`); the
    -- cascade is for the row that really goes.
    added_by        BIGINT      NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    text            BYTEA       NOT NULL
        CONSTRAINT assistant_facts_text_sealed
            CHECK (substr(text, 1, 1) = '\x01'::bytea),
    -- Little-endian f32s, sealed. NULL until the fact is first embedded:
    -- nothing is sent while the family's `ai_facts` is off, so a fact saved
    -- then is embedded the first time a question needs it.
    embedding       BYTEA
        CONSTRAINT assistant_facts_embedding_sealed
            CHECK (substr(embedding, 1, 1) = '\x01'::bytea),
    -- The deployment that made `embedding`. A fact embedded by another one
    -- lives in another space and is embedded again before it is compared.
    embedding_model TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT assistant_facts_embedded_whole
        CHECK ((embedding IS NULL) = (embedding_model IS NULL))
);

CREATE INDEX assistant_facts_family_idx ON assistant_facts (family_id, id);
CREATE INDEX assistant_facts_added_by_idx ON assistant_facts (added_by);
