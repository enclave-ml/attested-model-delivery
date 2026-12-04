# Messages between the app and the payload

The app talks to the payload in the VM over vsock port 5000. The Android
library does this for you; this page is for debugging it or writing another
client.

Each message is a u32 big-endian length, then one CBOR map with a `type`
field. A request gets any number of `data` replies, then one `ok` or `error`
(with a `message`). A connection can carry several requests, and the payload
serves one connection at a time.

| Request | Fields | `ok` reply |
| --- | --- | --- |
| `ready` | | |
| `restore` | | `model_id`, `version`; both `null` if no model is stored |
| `attest` | `nonce` | `certificates` (leaf first), `public_key` |
| `provision` | `manifest`, `release` | `next_index` |
| `chunk` | `index`, `final`, `ciphertext` | `next_index` |
| `prompt` | `prompt`; optional `max_tokens` (default 128), `temperature`, `top_k`, `top_p` | none: the text comes in `data` replies |

## Delivery

1. `attest` makes a fresh key pair and attests `SHA-256(nonce || public_key)`.
   Any earlier delivery in progress is dropped.
2. `provision` checks the manifest and release against the owner key in the
   APK's `assets/owner.pub`, and opens the content key. If the VM has this
   exact model stored, it loads it and returns the segment count: nothing more
   to send. Otherwise it returns `0`. Sent again with the same release, it
   returns where to resume.
3. `chunk` sends the segments in order. A wrong index or `final` flag is
   rejected and can be retried. A segment that fails authentication ends the
   delivery. After the last segment the payload checks the model's hash,
   stores it, and loads it before replying.

Only one `provision` is allowed per `attest`.

## Storage

The model and its manifest are kept in the VM's encrypted storage, which lasts
as long as the VM. After a restart, `restore` loads them without the server:
the payload checks the manifest with the owner key and the model's hash just
before loading it, and llama.cpp reads it all into VM memory at once. If
nothing is stored, or the copy is damaged, the host runs a delivery. A new
version replaces the stored one.

## Text

`data` replies carry `text` as bytes. A piece can end inside a UTF-8
character, so decode the joined pieces, not each one. `prompt` is passed to
the model as is: apply the model's chat template first.

Without `temperature`, or with 0, the payload always takes the likeliest
token, so the same prompt gets the same answer. With it, the payload picks
each token at random among the likeliest ones, narrowed by `top_k` and `top_p`
if given. Use your model's recommended values.
