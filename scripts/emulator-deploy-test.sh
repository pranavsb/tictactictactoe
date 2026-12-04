#!/usr/bin/env bash
# Deploys the real CDK stacks into a fresh AWS Emulator and checks them.
# Nothing touches a real AWS account: the emulator is account 000000000000
# on 127.0.0.1, and its state is gone when it stops.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)

trap '"$ROOT/scripts/emulator.sh" stop' EXIT
scripts/emulator.sh start
# shellcheck disable=SC1090
source <(scripts/emulator.sh env)
export NODE_EXTRA_CA_CERTS="$AWS_CA_BUNDLE" CDK_DEFAULT_ACCOUNT=000000000000 CDK_DEFAULT_REGION=us-east-1
acct=$(aws sts get-caller-identity --query Account --output text)
[[ "$acct" == "000000000000" ]] || { echo "not talking to the emulator (account $acct)"; exit 1; }

echo "== build the ARM Lambda"
export PATH="$HOME/.local/bin:$PATH"
cargo lambda build -q --release --arm64 --bin game-server

cd infra
echo "== cdk bootstrap"
npx cdk bootstrap aws://000000000000/us-east-1 > /tmp/uttt-boot.log 2>&1 || { tail -20 /tmp/uttt-boot.log; exit 1; }

# The emulator serves one region, so every stack goes to us-east-1 here.
# (No domain is passed, so the IAD-only certificate stack is not created.)
ctx=(-c gameRegion=us-east-1 -c siteRegion=us-east-1 -c githubRepo=me/uttt)
for s in UtttGame UtttSite UtttDeploy; do
  echo "== cdk deploy $s"
  npx cdk deploy "$s" --require-approval never "${ctx[@]}" > "/tmp/uttt-deploy-$s.log" 2>&1 \
    || { grep -E "FAILED|Error" "/tmp/uttt-deploy-$s.log" | head -10; exit 1; }
  aws cloudformation describe-stacks --stack-name "$s" --query 'Stacks[0].StackStatus' --output text
done

echo "== check what was created"
table=$(aws cloudformation describe-stacks --stack-name UtttGame \
  --query "Stacks[0].Outputs[?OutputKey=='TableName'].OutputValue" --output text)
aws dynamodb describe-table --table-name "$table" \
  --query 'Table.{billing:BillingModeSummary.BillingMode,keys:KeySchema[].AttributeName}' --output json
aws dynamodb describe-time-to-live --table-name "$table" --query 'TimeToLiveDescription' --output json
aws lambda list-functions --query 'Functions[?starts_with(FunctionName, `UtttGame`)].{runtime:Runtime,arch:Architectures[0],mem:MemorySize}' --output table
aws apigatewayv2 get-apis --query 'Items[].{name:Name,protocol:ProtocolType}' --output table
api=$(aws apigatewayv2 get-apis --query "Items[?ProtocolType=='WEBSOCKET'].ApiId | [0]" --output text)
aws apigatewayv2 get-routes --api-id "$api" --query 'Items[].RouteKey' --output text
aws apigatewayv2 get-stages --api-id "$api" --query 'Items[].{stage:StageName,rate:DefaultRouteSettings.ThrottlingRateLimit,burst:DefaultRouteSettings.ThrottlingBurstLimit}' --output table
bucket=$(aws cloudformation describe-stack-resources --stack-name UtttSite \
  --query "StackResources[?ResourceType=='AWS::S3::Bucket'].PhysicalResourceId | [0]" --output text)
aws s3api get-public-access-block --bucket "$bucket" --output json
aws iam get-role --role-name uttt-github-deploy \
  --query 'Role.AssumeRolePolicyDocument.Statement[0].Condition' --output json
echo "== OK"
