Read [CLAUDE.md](CLAUDE.md) for the shared instructions for all coding agents working in Unison.

## Numeric literals

Keep numbers inline when the code makes their purpose clear, such as a
coordinate index, a vector dimension or a sample point in a test. Give
a threshold, limit or tuning value a descriptive name with units where
relevant. For a one-off value, a short comment explaining the choice
can be clearer. Derive related counts from the data when practical.
Keep unrelated values independent even if they happen to be equal.

Apply this rule to library code, scripts, examples, tests and benchmarks.
