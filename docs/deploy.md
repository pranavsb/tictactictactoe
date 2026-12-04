# Deploying (not done yet)

Everything is ready, but nothing has been deployed to real AWS. These are the steps, in order.

## One-time setup

1. **Buy the domain** in Route 53. It creates a hosted zone. Note the zone ID.
2. **Sign in to the AWS account** in a terminal on your machine.
3. **Bootstrap CDK** in both regions:
   ```
   cd infra
   npx cdk bootstrap aws://<ACCOUNT>/ap-south-1 aws://<ACCOUNT>/us-east-1
   ```
4. **Create the GitHub deploy role** (needs the repo name):
   ```
   npx cdk deploy UtttDeploy -c githubRepo=<owner>/<repo>
   ```
   Copy the `DeployRoleArn` output.
5. **Add repo variables** in GitHub (Settings > Secrets and variables > Actions > Variables):
   `AWS_DEPLOY_ROLE_ARN`, `DOMAIN`, `HOSTED_ZONE_ID`.
6. **Push to `main`.** `.github/workflows/ci-deploy.yml` tests, builds and deploys.

Until step 5 is done, the workflow only runs tests. The deploy job is skipped.

## What gets deployed where

| Stack | Region | Contents |
|---|---|---|
| `UtttCert` | us-east-1 | Site certificate (CloudFront requires us-east-1) |
| `UtttSite` | ap-south-1 | S3 bucket, CloudFront, site DNS |
| `UtttGame` | ap-south-1 | WebSocket API, Lambda, DynamoDB, `api.` DNS |
| `UtttDeploy` | ap-south-1 | GitHub OIDC provider and deploy role (IAM is global) |

## Deploy by hand instead

```
cargo lambda build --release --arm64 --bin game-server
cd web && npm run wasm && VITE_WS_URL=wss://api.<DOMAIN> npm run build && cd ..
cd infra && npx cdk deploy UtttCert UtttGame UtttSite \
  -c domain=<DOMAIN> -c hostedZoneId=<ZONE_ID> -c siteDir=../web/dist
```

## Open choice

Only a live stage exists. A test stage (for example `beta.<DOMAIN>`) would need a second copy of the stacks with their own names; decide before going live.
