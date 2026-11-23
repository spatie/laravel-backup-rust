---
title: Infrastructure adapters
weight: 1
---

Choose and inject these implementations at application startup. There is no silent fallback to an in-memory service.

| Contract | Included adapter | Local behavior |
|---|---|---|
| `Cache` | `MemoryCache` | JSON values, TTL expiry at the deadline, explicit forget, injected monotonic clock |
| `Events` | `LocalEvents` | Named listeners run in registration order; the first error stops dispatch |
| `Gate` | `LocalGate` | Named policy closures receive principal id, guard, tenant, and resource; unknown abilities deny |
| `Disk` | `MemoryDisk` | Byte-preserving relative keys; rejects absolute paths, traversal segments, empty segments, backslashes, drive prefixes, and NUL |
| `Queue` | `MemoryQueue` | FIFO within each named queue; pop removes a job; no retries or acknowledgements |
| `Reporter` | `MemoryReporter` | Captures reports locally; no network requests |
| `ExceptionRenderer` | `JsonExceptionRenderer` | Status 500 with a generic production message; includes the supplied error text only when debug is explicitly true |

The gate does not implement roles or permissions. Policy authors must compare guards and tenants where required; the generic gate does not infer authorization semantics. The default-deny behavior is not a replacement for reviewing policies.

The disk has no actual filesystem, URLs, MIME detection, streaming, or conversion binaries. It validates logical keys only; a future filesystem adapter must separately handle symlinks and root containment. The queue does not run jobs and loses popped work on failure. A real worker and storage backend are required for reliable media processing.

The cache, event registry, disk, queue, and reporter have no size limits. Expired cache entries are removed when read or overwritten; there is no background eviction. Use them only in bounded local tests. Reports and debug messages are not redacted automatically. The error renderer emits JSON data, not an HTML error page.
