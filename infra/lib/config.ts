import * as cdk from 'aws-cdk-lib';

export interface DnsConfig {
  /** Apex domain bought in Route 53, e.g. tictactictactoe.com */
  domain: string;
  /** Route 53 hosted zone ID for that domain. */
  hostedZoneId: string;
}

export interface AppConfig {
  dns?: DnsConfig;
  /** Region for the WebSocket API, Lambda and table. */
  gameRegion: string;
  /** Region for the site bucket and CloudFront distribution. */
  siteRegion: string;
  stage: string;
  /** Folder with the Lambda `bootstrap` from `cargo lambda build --arm64`. */
  lambdaAsset: string;
  siteDir?: string;
  /** "owner/repo" on GitHub. Creates the deploy role when set. */
  githubRepo?: string;
}

/** Reads `-c key=value` context. */
export function readConfig(app: cdk.App): AppConfig {
  const ctx = (k: string): string | undefined => app.node.tryGetContext(k);
  const domain = ctx('domain');
  const hostedZoneId = ctx('hostedZoneId');
  if ((domain && !hostedZoneId) || (!domain && hostedZoneId)) {
    throw new Error('Pass both -c domain=... and -c hostedZoneId=..., or neither.');
  }
  const githubRepo = ctx('githubRepo');
  if (githubRepo && !/^[\w.-]+\/[\w.-]+$/.test(githubRepo)) {
    throw new Error('githubRepo must look like owner/repo');
  }
  return {
    dns: domain && hostedZoneId ? { domain, hostedZoneId } : undefined,
    // Mumbai: closest region to the first players (India).
    gameRegion: ctx('gameRegion') ?? 'ap-south-1',
    siteRegion: ctx('siteRegion') ?? ctx('gameRegion') ?? 'ap-south-1',
    stage: ctx('stage') ?? 'prod',
    lambdaAsset: ctx('lambdaAsset') ?? '../target/lambda/game-server',
    siteDir: ctx('siteDir'),
    githubRepo,
  };
}
