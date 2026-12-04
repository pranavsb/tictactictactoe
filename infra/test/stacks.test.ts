import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import * as cdk from 'aws-cdk-lib';
import { Match, Template } from 'aws-cdk-lib/assertions';
import { CertStack } from '../lib/cert-stack';
import { DeployStack } from '../lib/deploy-stack';
import { GameStack } from '../lib/game-stack';
import { SiteStack } from '../lib/site-stack';

const env = { account: '111111111111', region: 'us-east-1' };
const dns = { domain: 'example.com', hostedZoneId: 'Z0000000000000' };

function fakeLambdaAsset(): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'uttt-lambda-'));
  fs.writeFileSync(path.join(dir, 'bootstrap'), '');
  return dir;
}

describe('CertStack + SiteStack across regions', () => {
  const app = new cdk.App();
  const cert = new CertStack(app, 'Cert', { env, dns, crossRegionReferences: true });
  const site = new SiteStack(app, 'SiteBom', {
    env: { ...env, region: 'ap-south-1' },
    dns,
    certificate: cert.certificate,
    crossRegionReferences: true,
  });

  test('certificate is in us-east-1, site in ap-south-1', () => {
    expect(cert.region).toBe('us-east-1');
    expect(site.region).toBe('ap-south-1');
    Template.fromStack(cert).hasResourceProperties('AWS::CertificateManager::Certificate', { DomainName: 'example.com' });
    Template.fromStack(site).resourceCountIs('AWS::CertificateManager::Certificate', 0);
  });

  test('a custom domain without the certificate is refused', () => {
    expect(() => new SiteStack(new cdk.App(), 'NoCert', { env, dns })).toThrow(/CertStack/);
  });
});

describe('SiteStack', () => {
  const app = new cdk.App();
  const cert = new CertStack(app, 'Cert', { env, dns, crossRegionReferences: true });
  const t = Template.fromStack(
    new SiteStack(app, 'Site', { env: { ...env, region: 'ap-south-1' }, dns, certificate: cert.certificate, crossRegionReferences: true }),
  );

  test('bucket blocks all public access and needs TLS', () => {
    t.hasResourceProperties('AWS::S3::Bucket', {
      PublicAccessBlockConfiguration: {
        BlockPublicAcls: true,
        BlockPublicPolicy: true,
        IgnorePublicAcls: true,
        RestrictPublicBuckets: true,
      },
    });
    t.hasResourceProperties('AWS::S3::BucketPolicy', {
      PolicyDocument: {
        Statement: Match.arrayWith([
          Match.objectLike({ Effect: 'Deny', Condition: { Bool: { 'aws:SecureTransport': 'false' } } }),
        ]),
      },
    });
  });

  test('only CloudFront may read the bucket', () => {
    const policies = t.findResources('AWS::S3::BucketPolicy');
    for (const p of Object.values(policies)) {
      for (const s of (p as any).Properties.PolicyDocument.Statement) {
        if (s.Effect === 'Allow' && s.Action === 's3:GetObject') {
          expect(s.Principal).toEqual({ Service: 'cloudfront.amazonaws.com' });
          expect(s.Condition).toBeDefined();
        }
      }
    }
    t.resourceCountIs('AWS::CloudFront::OriginAccessControl', 1);
  });

  test('HTTPS only, TLS 1.2+, custom domain', () => {
    t.hasResourceProperties('AWS::CloudFront::Distribution', {
      DistributionConfig: Match.objectLike({
        Aliases: ['example.com'],
        DefaultCacheBehavior: Match.objectLike({ ViewerProtocolPolicy: 'redirect-to-https' }),
        ViewerCertificate: Match.objectLike({ MinimumProtocolVersion: 'TLSv1.2_2021' }),
      }),
    });
    t.resourceCountIs('AWS::Route53::RecordSet', 2);
  });
});

describe('GameStack', () => {
  const t = Template.fromStack(
    new GameStack(new cdk.App(), 'Game', { env, dns, stage: 'prod', lambdaAsset: fakeLambdaAsset() }),
  );

  test('table is on-demand with TTL on expiresAt', () => {
    t.hasResourceProperties('AWS::DynamoDB::GlobalTable', {
      BillingMode: 'PAY_PER_REQUEST',
      TimeToLiveSpecification: { AttributeName: 'expiresAt', Enabled: true },
      KeySchema: [
        { AttributeName: 'pk', KeyType: 'HASH' },
        { AttributeName: 'sk', KeyType: 'RANGE' },
      ],
    });
  });

  test('Rust Lambda on ARM', () => {
    t.hasResourceProperties('AWS::Lambda::Function', {
      Runtime: 'provided.al2023',
      Architectures: ['arm64'],
      Handler: 'bootstrap',
      MemorySize: 128,
    });
  });

  test('WebSocket API with three routes and throttling', () => {
    t.hasResourceProperties('AWS::ApiGatewayV2::Api', { ProtocolType: 'WEBSOCKET' });
    for (const key of ['$connect', '$disconnect', '$default']) {
      t.hasResourceProperties('AWS::ApiGatewayV2::Route', { RouteKey: key });
    }
    t.hasResourceProperties('AWS::ApiGatewayV2::Stage', {
      StageName: 'prod',
      DefaultRouteSettings: Match.objectLike({ ThrottlingRateLimit: 50, ThrottlingBurstLimit: 100 }),
    });
  });

  test('Lambda may post to connections', () => {
    t.hasResourceProperties('AWS::IAM::Policy', {
      PolicyDocument: {
        Statement: Match.arrayWith([Match.objectLike({ Action: 'execute-api:ManageConnections' })]),
      },
    });
  });

  test('api subdomain', () => {
    t.hasResourceProperties('AWS::ApiGatewayV2::DomainName', { DomainName: 'api.example.com' });
  });
});

describe('DeployStack', () => {
  const t = Template.fromStack(new DeployStack(new cdk.App(), 'Deploy', { env, githubRepo: 'me/uttt' }));

  test('only main of one repo can assume the role', () => {
    t.hasResourceProperties('AWS::IAM::Role', {
      AssumeRolePolicyDocument: {
        Statement: [
          Match.objectLike({
            Action: 'sts:AssumeRoleWithWebIdentity',
            Condition: {
              StringEquals: {
                'token.actions.githubusercontent.com:aud': 'sts.amazonaws.com',
                'token.actions.githubusercontent.com:sub': 'repo:me/uttt:ref:refs/heads/main',
              },
            },
          }),
        ],
      },
    });
  });

  test('role can only assume CDK bootstrap roles', () => {
    t.hasResourceProperties('AWS::IAM::Policy', {
      PolicyDocument: {
        Statement: [
          {
            Action: 'sts:AssumeRole',
            Effect: 'Allow',
            Resource: { 'Fn::Join': ['', ['arn:', { Ref: 'AWS::Partition' }, ':iam::111111111111:role/cdk-*']] },
          },
        ],
      },
    });
  });
});
