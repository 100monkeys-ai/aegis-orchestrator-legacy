-- Migration 084: every stored profile starts with no aegis tools (P1).
--
-- Every profile now governs the `aegis` family: an `aegis.` tool is
-- admitted only when the profile's allow-list names it. This removes every
-- `aegis.` entry from every stored profile's `tools` (a JSON array of
-- strings), so each profile holds no aegis tool until its person grants
-- one. Every other entry is kept, in its order. No other column changes.
--
-- Before P1 a pattern was accepted only for a family of the profile's
-- bindings, so an `aegis.` entry could be stored only beside a binding whose
-- provider is named `aegis`. This makes the state certain all the same.
--
-- Forward-only and idempotent: a second run finds nothing to remove.

UPDATE profiles
SET tools = COALESCE(
    (
        SELECT jsonb_agg(entry.value ORDER BY entry.position)
        FROM jsonb_array_elements(profiles.tools) WITH ORDINALITY AS entry(value, position)
        WHERE NOT (
            jsonb_typeof(entry.value) = 'string'
            AND left(entry.value #>> '{}', 6) = 'aegis.'
        )
    ),
    '[]'::jsonb
)
WHERE jsonb_typeof(tools) = 'array'
  AND EXISTS (
      SELECT 1
      FROM jsonb_array_elements(profiles.tools) AS entry(value)
      WHERE jsonb_typeof(entry.value) = 'string'
        AND left(entry.value #>> '{}', 6) = 'aegis.'
  );
