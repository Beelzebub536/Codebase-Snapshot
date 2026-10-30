# Codebase Snapshot

## Structure

```
project/
├── README.md
├── node_modules/ [excluded]
├── src/
│   ├── main.rs
│   └── util.py
└── web/
    ├── app.ts
    └── index.html
```

---

## Files

### `README.md`

````
# Demo

```sh
cargo run
```
````

### `src/main.rs`

```rust
fn main() {
    let name = "world";
    println!("hello {name}");
}
```

### `src/util.py`

```python
"""Utility helpers."""

def add(a, b):
    """Return a + b."""
    return a + b
```

### `web/app.ts`

```typescript
export const greet = (n: string): string => `hi ${n}`;
```

### `web/index.html`

```html
<html><body><h1>Hi</h1></body></html>
```

