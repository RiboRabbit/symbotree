# Orders guide

You SHOULD authenticate with a bearer token before calling write endpoints.

## Create order

POST /orders accepts sku and qty. Prefer the OpenAPI contract over this prose.

## Examples

EXAMPLE: curl -X POST /orders -d '{"sku":"abc","qty":1}'
