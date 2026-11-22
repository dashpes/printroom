# Checkout service: release 2.4 readiness

Release 2.4 is [ready to ship]{.green .bg-green} after one open item. The payment retry fix is in, and the load test passed at ==1,200 requests per second==, which is 20% above the target.

> [!WARNING]
> The database migration locks the `orders` table for about 40 seconds. Run it in the maintenance window.

## Test results

| Suite | Result | Time | Notes |
| --- | --- | --- | --- |
| Unit | [412 passed]{.green} | 38 s | |
| Integration | [96 passed]{.green} | 4 min | |
| End to end | [1 flaky]{.orange} | 9 min | Timeout in the coupon flow |
| Load | [passed]{.green} | 15 min | p95 latency 180 ms |

## What changed

- Payment retries now use the idempotency key, so a retry cannot charge a card twice.
- The cart total comes from the server. The client value was [wrong for mixed currencies]{.red}.
- The receipt email has the tax line.

> [!TIP]
> To see the retry path, set `PAYMENT_FAIL_RATE=0.3` in the staging environment.

## Before the release

- [x] Merge the retry fix
- [x] Run the load test
- [ ] Find the cause of the flaky coupon test
- [ ] Schedule the migration window

## Rollback

```sh
kubectl rollout undo deployment/checkout
```

The migration is backward compatible, so a rollback does not need a schema change.[^1]

[^1]: The new `retry_count` column has a default value, and version 2.3 does not read it.
