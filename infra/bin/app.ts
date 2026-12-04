#!/usr/bin/env node
import * as cdk from 'aws-cdk-lib';
import { CertStack } from '../lib/cert-stack';
import { readConfig } from '../lib/config';
import { DeployStack } from '../lib/deploy-stack';
import { GameStack } from '../lib/game-stack';
import { SiteStack } from '../lib/site-stack';

const app = new cdk.App();
const cfg = readConfig(app);
const account = process.env.CDK_DEFAULT_ACCOUNT;

// Only the CloudFront certificate has to be in us-east-1. Everything else
// lives near the players (ap-south-1 by default).
const cert = cfg.dns
  ? new CertStack(app, 'UtttCert', {
      env: { account, region: 'us-east-1' },
      dns: cfg.dns,
      crossRegionReferences: true,
    })
  : undefined;

new SiteStack(app, 'UtttSite', {
  env: { account, region: cfg.siteRegion },
  dns: cfg.dns,
  certificate: cert?.certificate,
  siteDir: cfg.siteDir,
  crossRegionReferences: cert !== undefined,
});

new GameStack(app, 'UtttGame', {
  env: { account, region: cfg.gameRegion },
  dns: cfg.dns,
  stage: cfg.stage,
  lambdaAsset: cfg.lambdaAsset,
});

if (cfg.githubRepo) {
  // IAM is global; the stack's region only says where CloudFormation runs it.
  new DeployStack(app, 'UtttDeploy', {
    env: { account, region: cfg.siteRegion },
    githubRepo: cfg.githubRepo,
  });
}

cdk.Tags.of(app).add('app', 'tictactictactoe');
