# TinySquosh MCP reference

[Connect a client](../README.md#mcp-integration) and keep TinySquosh open while using these tools.

## Tools

| Tool | Input | Result |
|---|---|---|
| `compress_images` | `idempotencyKey`, exactly one of `paths` or `images`, optional `settings` | Persisted job, returned immediately |
| `list_jobs` | Optional `includeArchived`, `cursor`, `limit` | Paginated batches |
| `get_job` | `jobId`, optional `waitMs` (0–30000) | Current state; timeout keeps the same job |
| `cancel_job` | `jobId` | Cancels pending work; ready results remain |
| `recompress_images` | `jobId`, `images` with `imageId` and observed `revision`, full desired `settings` | Re-queues selected files from retained originals. Returns the updated job |
| `export_job` | `jobId`, optional `imageId` | Batch ZIP by default, or one ready image in its output format. Returns `export.key`, filename, byte size, included names, excluded count and local `filePath` |
| `read_export` | `exportKey`, optional byte `offset` and `maxBytes` | Base64 chunk, total byte size and next offset, or `null` at the end |
| `delete_job` | `jobId` | Erases one finished, partial, failed or cancelled batch and its managed files. An absent job is already deleted |

```json
{
  "idempotencyKey": "homepage-images-v1",
  "paths": ["/your/approved/folder/hero.jpg"],
  "settings": {
    "format": "webp",
    "quality": 78,
    "width": 1600,
    "lockAspect": true,
    "metadata": "strip"
  }
}
```

Resize dimensions must not exceed the source. Omit `format` to retain source
format; defaults are JPEG 80, WebP 78 and PNG lossless. `metadata` accepts
`strip` (default), `colorProfile` or `preserve`. Inline `images` contain
`{ "name": "hero.jpg", "dataBase64": "..." }`. Reuse the same idempotency key
when retrying one intent; reusing it with different bytes/settings is rejected.
All HTTP JSON bodies are limited to 48 MiB, including base64 overhead: use path
submissions or smaller batches for large inputs. Current MCP 2026-07-28 and
legacy 2025-11-25 clients are covered via the official Rust SDK. Browser-origin
MCP requests are rejected; use an agent/native client, not a web-page fetch.

## Tune and retrieve an existing image

1. Call `get_job` with `waitMs: 30000`. For a size target, compare each ready image's `outputBytes` with the target.
2. Call `recompress_images`, for example with `{"jobId":"…","images":[{"imageId":"…","revision":1}],"settings":{"format":"webp","quality":65,"width":1200}}`. Use the ID and revision from `job.images`. Start from the image's current `settings` to retain existing options. Omitted fields take their normal defaults. After a lost response, retry with the same revisions and settings. On `CONFLICT`, read the job again before changing it.
3. Poll `get_job` again. Call `export_job` with the job ID for a ZIP or include an image ID for the individual file. The same output selection and revisions return the same export key. Save the result before deleting the batch.
4. A client without filesystem access can call `read_export` with `{"exportKey":"…","offset":0,"maxBytes":3072}`. Decode each `dataBase64` chunk separately, append its bytes and use the returned `nextOffset` for the next call. A null offset marks completion. Chunk sizes range from 1 to 196608 bytes, with a 3072-byte default. Resume an interrupted download from the last confirmed byte offset. After eviction or restart, prepare the export again and resume only if its key still matches.
5. Call `delete_job` to free workspace capacity. Active jobs return `CONFLICT`. The external source files and any copies already saved by the client remain available.

Prepared exports expire on restart, deletion of their source images, or eviction from the 16-export cache. Copy the file or finish downloading it before clearing the batch.
