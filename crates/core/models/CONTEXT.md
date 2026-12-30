# crates/core/models - model files built into the reader

One job: hold the model files that `src/model.rs` builds into the program, exactly as their makers publish them. Nothing here is downloaded at build or run time ([0007](../../../docs/decisions/0007-no-network-access.md)).

## What's here

| Folder | What it is | Source | License |
|---|---|---|---|
| `en_PP-OCRv5_mobile_rec/` | PaddleOCR's PP-OCRv5 English text-line recognizer: reads one line of text from a crop ([0009](../../../docs/decisions/0009-line-model-for-code-text.md)) | [PaddlePaddle/en_PP-OCRv5_mobile_rec_onnx](https://huggingface.co/PaddlePaddle/en_PP-OCRv5_mobile_rec_onnx) | Apache-2.0, credited in [NOTICE](../../../NOTICE) |

## Files

| File | Bytes | SHA-256 |
|---|---|---|
| `en_PP-OCRv5_mobile_rec/inference.onnx` | 7,848,423 | `b5f833dfc5d0eb71da397b4efa06ebeee9b431b690a47d6af40d77d8eabc557f` |
| `en_PP-OCRv5_mobile_rec/inference.yml` | 3,964 | `27e91d0582f40168aa218303c76e184bc78fa7a5d105aad0cfbad8458b441067` |

`inference.onnx` is the network. `inference.yml` holds its settings; the reader uses only its `character_dict` list, the 436 characters the model can output.

Do NOT edit these files. `.gitattributes` keeps them byte-for-byte, so the checksums above prove they're the published ones. To change models, add a new folder and record why in a new decision.

## Check

Each file's SHA-256 (`Get-FileHash` or `sha256sum`) matches the table, and `cargo test -p snipscrub-core` passes: one test reads the character list from `inference.yml`.
