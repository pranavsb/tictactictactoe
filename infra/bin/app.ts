#!/usr/bin/env node
import * as cdk from 'aws-cdk-lib';
import { readConfig } from '../lib/config';
import { DeployStack } from '../lib/deploy-stack';
import { GameStack } from '../lib/game-stack';
import { SiteStack } from '../lib/site-stack';

const app = new cdk.App();
const cfg = readConfig(app);
const account = process.env.CDK_DEFAULT_ACCOUNT;

new SiteStack(app, 'UtttSite', {
  env: { account, region: 'us-east-1' },
  dns: cfg.dns,
  siteDir: cfg.siteDir,
});

new GameStack(app, 'UtttGame', {
  env: { account, region: cfg.gameRegion },
  dns: cfg.dns,
  stage: cfg.stage,
  lambdaAsset: cfg.lambdaAsset,
});

if (cfg.githubRepo) {
  new DeployStack(app, 'UtttDeploy', {
    env: { account, region: 'us-east-1' },
    githubRepo: cfg.githubRepo,
  });
}

cdk.Tags.of(app).add('app', 'tictactictactoe');
