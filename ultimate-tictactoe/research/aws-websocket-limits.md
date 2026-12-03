# API Gateway WebSocket limits and pricing

## Quotas (source: https://docs.aws.amazon.com/apigateway/latest/developerguide/apigateway-execution-service-websocket-limits-table.html, read 2026-12-03)
| Item | Limit | Effect on design |
|---|---|---|
| Idle connection timeout | 10 minutes, fixed | Client ping every ~5 min |
| Connection duration | 2 hours, fixed | Long games reconnect through the rejoin path |
| New connections/s per account per Region | 500, can raise | Far above need |
| Concurrent connections | No cap (set by rate x 2 h) | Scales on its own |
| Frame size | 32 KB | Messages are < 1 KB |
| Integration timeout | 29 s max | Lambda handlers are short |
| Stages per API | 10 | Room for beta + prod |

## Pricing
- Free tier (from aws.amazon.com/api-gateway/pricing, read 2026-12-03): 1M messages and 750,000 connection minutes per month, for 12 months. Customers new after 2025-07-15 get credits instead.
- Per-unit prices did not load from the page (rendered by script). From memory, unverified: $1.00 per million messages, $0.25 per million connection minutes, messages metered in 32 KB steps (us-east-1).
- Close the gap: check the price table in the AWS Pricing Calculator before launch.
