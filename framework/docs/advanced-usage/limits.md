---
title: Scope and limits
weight: 2
---

This is a local preparation tool. It does not claim Laravel feature parity or binary/source compatibility. There is no access to a target Rust framework API and no evidence that these chosen interfaces match it.

This repository contains shared foundations, not package ports. The examples below illustrate how packages could use them:

| Candidate | Shared building blocks available | Work still needed after approval |
|---|---|---|
| package-tools | Providers, config, command registry, schema/migration contracts | Package metadata DSL, publishing, discovery, views, assets, routes, translations |
| ignition | Error-reporting and rendering boundaries, events | Error UI, stack/context capture, log/query/job instrumentation, safe solution execution, external reporting |
| permission | Gate context, cache, model/pivot persistence, composite unique constraints | Roles/permissions, relationships, guards/teams behavior, invalidation, middleware, Blade integration |
| activitylog | Model lifecycle notifications, JSON attributes, polymorphic references, transactions, scoped services | Dirty tracking, activity records, actor context, batching, reliable after-commit audit events |
| medialibrary | Byte disk, named queue transport, model metadata, events, commands | Media collections, upload handling, image/video engines, durable workers, responsive images, views |

SQL support is SQLite only. The schema API creates tables but does not alter/drop them or express foreign keys, nonunique indexes, or database-specific features. Models use integer ids only. Migration names are journaled without checksums; migrations are forward-only and independent, not one atomic batch. The database owns transactions; nested transactions return an error.

Providers, the container, event dispatcher, database, disk, queue, and reporter are single-threaded application objects. Services themselves use `Send + Sync` to permit later backend choices, and the memory cache uses a mutex. This is not an async web runtime. The design does not promise concurrent request safety, dependency autowiring, global facades, an ORM query language, collection macros, validation, scheduling, translations, view compilation, or filesystem publishing.

The SQLite adapter is caller-owned and passed to `Models` explicitly. Its connection is not `Send + Sync`, so it cannot be bound directly in the typed service container. The application's persistence boundary owns it rather than hiding it in a global database facade. A concurrent framework adapter will need a connection pool and a deliberate transaction scope.

Only JSON error response data is generated; there is no rendered UI to inspect. No private roadmap details or target release claims belong in these files. Keep the repository private and do not publish the crates without explicit approval.
