# Embedding providers

Semantic search normally embeds notes locally with `BAAI/bge-small-en-v1.5`
through ONNX (weights cached under `<db dir>/models`). An OpenAI-compatible
HTTP endpoint can be used instead. The same backend is used for indexing,
prompt search, note search and warm-up, so a search never compares a query
vector against a differently produced index.

## Configure a provider

Set `semantic.provider` in `require("mesh-nvim").setup()`:

```lua
require("mesh-nvim").setup({
  vaults = { default = "zettel", zettel = { name = "zettel", dir = "~/zettel" } },
  semantic = {
    provider = {
      kind = "opencode-go",             -- "onnx" | "openai" | "opencode-go"
      model = "text-embedding-3-small", -- optional; this is the default
      -- dim = 1536,                    -- optional; otherwise known/probed
      -- batch = 64,                    -- inputs per HTTP request
      -- api_key_env = "OPENCODE_API_KEY", -- default
    },
  },
})
```

`kind = "opencode-go"` presets:

- URL: `https://opencode.ai/inference/go/openai/v1/embeddings`
- Model: `text-embedding-3-small`
- Key: `OPENCODE_API_KEY` (override with `api_key_env`)

Use your **Console personal API key** from <https://opencode.ai/console>. An
OpenCode device-flow OAuth access token works until it expires; it is not a
durable source. On this machine `~/secrets.env` is sourced by interactive
shells, so add the key there rather than to the Nix-tracked config:

```sh
# ~/secrets.env (chmod 600, kept outside the repo and the Nix store)
OPENCODE_API_KEY=...
```

`kind = "openai"` works with any OpenAI-compatible endpoint; `url` is required
and the API key is optional (local servers such as Ollama need none):

```lua
semantic = {
  provider = {
    kind = "openai",
    url = "http://localhost:11434/v1/embeddings",
    model = "nomic-embed-text",
    dim = 768,
  },
}
```

### Environment variables

The Lua table exports these variables into the Neovim process. Both the
embedding worker thread and search calls read them, so setting them directly
is also supported — useful for the CLI and for scripts:

| Variable | Meaning |
| --- | --- |
| `MESH_EMBED_PROVIDER` | `onnx` (default), `openai`, `opencode-go` |
| `MESH_EMBED_URL` | Full embeddings endpoint (required for `openai`) |
| `MESH_EMBED_MODEL` | Model id sent in the request |
| `MESH_EMBED_API_KEY` | Bearer token; takes precedence over the env var below |
| `MESH_EMBED_API_KEY_ENV` | Variable to read the key from (default `OPENCODE_API_KEY`) |
| `MESH_EMBED_DIM` | Declared vector dimension (otherwise known models use a table and unknown models are probed with one tiny request) |
| `MESH_EMBED_BATCH` | Inputs per request (default 64) |

The key is never written to a config file by this plugin. `EmbedConfig`'s
`Debug` output redacts it.

CLI example:

```sh
MESH_EMBED_PROVIDER=opencode-go OPENCODE_API_KEY=... \
  mesh embed --vault ~/zettel --db /tmp/copy.duckdb
```

`mesh embed --warm` loads the local model, or, for a remote provider, makes one
tiny request to validate the endpoint, credentials and model.

## Re-embedding behaviour

Embeddings are incremental. On each refresh all chunks are rebuilt from the
vault, but only chunks missing from `embeddings` or whose `text_hash` changed
are sent to the provider; obsolete chunks are removed. So editing one note
does **not** re-embed the vault.

`embedding_state` records the model id (`<model>@<host>`, or the ONNX model
name) and dimension. If either changes, all vectors are cleared once and the
whole vault is re-embedded in the same refresh. Switching between local and
remote therefore costs one full index; switching back does too. This is
intentional — vectors from different models are not comparable.

A remote response whose vector length differs from the configured/known
dimension is an error rather than a silent all-zero similarity score.

## Known dimensions

| Model | Dimension |
| --- | --- |
| `text-embedding-3-small`, `codestral-embed` | 1536 |
| `text-embedding-3-large`, `gemini-embedding-001`, `gemini-embedding-2` | 3072 |
| `qwen3-embedding-8b` | 4096 |
| `mistral-embed` | 1024 |

Other models are probed once per process. Set `dim` or `MESH_EMBED_DIM` to skip
the probe.

## Provider comparison

Measured with `tests/semantic_eval.lua` against copies of `zettel.duckdb`
(691 notes, 2,535 chunks); the live database was not modified. Queries and
expected notes are in [`semantic-eval.md`](semantic-eval.md). Index time is a
cold full embed; query time is the mean of 22 searches, including the remote
query-embedding request.

| Backend | Model (dim) | First index | A recall@20 / MRR | B recall@20 / MRR | Mean query A / B |
| --- | --- | --- | --- | --- | --- |
| ONNX (local) | bge-small-en-v1.5 (384) | 56 s | 9/10, 0.750 | 12/12, 0.903 | 247 / 161 ms |
| OpenCode Go | text-embedding-3-small (1536) | 136 s | 8/10, 0.700 | 12/12, 1.000 | 675 / 637 ms |
| OpenCode Go | qwen3-embedding-8b (4096) | 234 s | **10/10, 0.833** | 12/12, 0.764 | 968 / 1053 ms |
| OpenCode Go | gemini-embedding-2 (3072) | 167 s | 9/10, 0.800 | 12/12, 0.944 | 1191 / 1170 ms |

- **qwen3-embedding-8b** is the only model that finds all 22 expected notes and
  the strongest on the hand-written conceptual set A. It costs the most to
  index once and has the largest vectors, so searches are ~300 ms slower than
  `text-embedding-3-small`.
- **text-embedding-3-small** is the fastest remote option and ranks every
  title query first, but misses two set-A queries entirely.
- **gemini-embedding-2** has the best balanced MRR and finds the Marx
  reification note at rank 1; it also misses "Hegel doctrine of essence and
  actuality", which only qwen3 finds (rank 2). It is the most expensive at
  list price.
- Local ONNX remains much faster to index and query. Remote search adds one
  network round trip per query; the corpus scan is still linear in chunk count.

Switch models by changing `semantic.provider.model` (or `MESH_EMBED_MODEL`);
the next refresh rebuilds the index once for the new vector space.
