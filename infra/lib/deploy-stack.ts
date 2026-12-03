import * as cdk from 'aws-cdk-lib';
import * as iam from 'aws-cdk-lib/aws-iam';
import { Construct } from 'constructs';

export interface DeployStackProps extends cdk.StackProps {
  /** "owner/repo" on GitHub. */
  githubRepo: string;
}

/**
 * Lets GitHub Actions deploy without stored AWS keys (OIDC).
 * Only pushes to `main` of one repo can take the role.
 * Note: an account can hold one GitHub OIDC provider. If one exists,
 * import it instead of creating a second.
 */
export class DeployStack extends cdk.Stack {
  constructor(scope: Construct, id: string, props: DeployStackProps) {
    super(scope, id, props);

    // Native CloudFormation resource: no helper Lambda that fetches thumbprints.
    // AWS no longer checks thumbprints for GitHub's OIDC issuer.
    const provider = new iam.OidcProviderNative(this, 'GitHubOidc', {
      url: 'https://token.actions.githubusercontent.com',
      clientIds: ['sts.amazonaws.com'],
    });
    const providerArn = `arn:${this.partition}:iam::${this.account}:oidc-provider/token.actions.githubusercontent.com`;

    const role = new iam.Role(this, 'DeployRole', {
      roleName: 'uttt-github-deploy',
      maxSessionDuration: cdk.Duration.hours(1),
      // The provider's ARN is fixed by its URL, so build it instead of using Ref.
      // Same value on AWS; AWS Emulator returns a stack-made ID for Ref instead.
      assumedBy: new iam.WebIdentityPrincipal(providerArn, {
        StringEquals: {
          'token.actions.githubusercontent.com:aud': 'sts.amazonaws.com',
          'token.actions.githubusercontent.com:sub': `repo:${props.githubRepo}:ref:refs/heads/main`,
        },
      }),
    });

    // `cdk deploy` works through the roles `cdk bootstrap` made. That is all this role may do.
    role.addToPolicy(
      new iam.PolicyStatement({
        actions: ['sts:AssumeRole'],
        resources: [`arn:${this.partition}:iam::${this.account}:role/cdk-*`],
      }),
    );

    role.node.addDependency(provider);

    new cdk.CfnOutput(this, 'DeployRoleArn', { value: role.roleArn });
  }
}
