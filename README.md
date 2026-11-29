# ![TinySquosh — local batch image compression for desktop and MCP](docs/media/tinysquosh-cover.webp)

Drop JPEG, PNG or WebP files into TinySquosh, or send them from a coding agent through MCP. Both use the same local workspace.

The alpine print above goes from **350 KiB JPEG to 107 KiB WebP** at quality 78. Both images are 1200 × 800.

[Run locally](#run-locally) · [Connect an agent](#mcp-integration) · [Tool reference](docs/mcp.md)

## Run locally

From a checkout, install Bun 1.4.4, Node.js 22.12 or newer, stable Rust (1.90 or newer) and the native build tools for your OS. [Platform prerequisites for macOS, Windows and Linux](docs/local-development.md#platform-prerequisites)

```sh
bun install --frozen-lockfile --ignore-scripts
bun run tauri dev
```

Choose **Try a sample batch** or drop in your own JPEG, PNG and WebP files. Click an image and drag the split handle in the Inspector. You can preview a new quality or size before applying it to the selected files. **Download all** saves the ready images as a ZIP. The save button on each row exports just that image.

<details>
<summary>Watch the 13-second demo</summary>

![TinySquosh comparing original and optimized images, adjusting the quality of one file and exporting the batch as a ZIP.](docs/media/tinysquosh-workflow.gif)

</details>

Remember the Squoosh web app? TinySquosh uses some of the **same compression tools**, including MozJPEG and OxiPNG, and lets you optimize a whole batch of images at once.

## MCP integration

The desktop app hosts a local Model Context Protocol (MCP) server. Keep TinySquosh open, then go to **Settings → Local MCP server**. Copy the endpoint and private token to a client that supports Streamable HTTP. Set the `Authorization` header to `Bearer YOUR_LOCAL_TOKEN`.

Grant an image folder in Settings to let your agent submit file paths. You can also submit images inline. A fresh workspace has no folder grants.

**Connecting Codex on macOS** — copy the token from Settings, then run these commands in Bash or Zsh. Use the endpoint shown in Settings if you changed the port.

```sh
export TINYSQUOSH_MCP_TOKEN="$(pbpaste)"
codex mcp add tinysquosh --url http://127.0.0.1:47832/mcp \
  --bearer-token-env-var TINYSQUOSH_MCP_TOKEN
codex
```

Give your agent the paths to two images in the approved folder and try this prompt.

> Convert these two images to WebP at quality 78. Tell me which one is larger and leave the batch open so I can compare them.

After inspecting the result, you can ask the agent to recompress one image from its original and export the updated batch. [Tool arguments, retries and resumable exports](docs/mcp.md)

## Formats and limits

| Feature | Supported |
| --- | --- |
| Input and output | Static JPEG, PNG and WebP. JPEG and WebP have adjustable quality. PNG encoding is lossless. |
| Resizing | Downscale by width, height or bounding box. Aspect ratio is locked by default. |
| Metadata | Strip by default, keep only the color profile, or preserve supported EXIF and XMP tags, including GPS. |
| Batch size | Up to 100 files and 512 MiB per batch. Each source can be up to 32 MiB, 24 megapixels and 16,384 px per axis. |
| Workspace | Up to 250 retained images, including archived batches. TinySquosh keeps private working copies and preserves your source files. |

## Project guide

- [Build installers](docs/local-development.md#build-installers) for macOS, Windows or Linux.
- [Back up and restore a workspace](docs/local-development.md#backup-and-restore), including its images and job history.
- [Read the verification results](docs/verification.md) for platform coverage, codec measurements and offline tests.
- [Review local file access and security](docs/security.md) or [contribute a fix](CONTRIBUTING.md).

Licensed under [Apache 2.0](LICENSE).
