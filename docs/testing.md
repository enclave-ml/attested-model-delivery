# Tests

None of these need a phone. Run them from the repository root. You need Python
3.10 or later and Rust.

Formats, in Rust and Python:

```bash
(cd protocol/rust && cargo test)
(cd protocol/python && pip install -e ".[test]" && pytest)
```

VM payload:

```bash
(cd vm && cargo test)
```

Server:

```bash
pip install ./protocol/python -e "./server[test]"
(cd server && pytest)
```

Android library and demo app, in the builder image:

```bash
(cd demo && ../builder/build.sh ./gradlew :pvm:testDebugUnitTest :app:assembleDebug)
```
