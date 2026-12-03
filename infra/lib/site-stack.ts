import * as cdk from 'aws-cdk-lib';
import * as acm from 'aws-cdk-lib/aws-certificatemanager';
import * as cloudfront from 'aws-cdk-lib/aws-cloudfront';
import * as origins from 'aws-cdk-lib/aws-cloudfront-origins';
import * as route53 from 'aws-cdk-lib/aws-route53';
import * as targets from 'aws-cdk-lib/aws-route53-targets';
import * as s3 from 'aws-cdk-lib/aws-s3';
import * as s3deploy from 'aws-cdk-lib/aws-s3-deployment';
import { Construct } from 'constructs';
import { DnsConfig } from './config';

export interface SiteStackProps extends cdk.StackProps {
  dns?: DnsConfig;
  /** Built web app (web/dist). Skipped when unset. */
  siteDir?: string;
}

/**
 * Static site: private S3 bucket behind CloudFront.
 * Must be in us-east-1 because CloudFront only takes certificates from there.
 */
export class SiteStack extends cdk.Stack {
  public readonly distribution: cloudfront.Distribution;

  constructor(scope: Construct, id: string, props: SiteStackProps) {
    super(scope, id, props);

    const bucket = new s3.Bucket(this, 'SiteBucket', {
      blockPublicAccess: s3.BlockPublicAccess.BLOCK_ALL,
      encryption: s3.BucketEncryption.S3_MANAGED,
      enforceSSL: true,
      versioned: false,
      // Site files are rebuilt from git on every deploy; nothing to keep.
      removalPolicy: cdk.RemovalPolicy.DESTROY,
      autoDeleteObjects: true,
    });

    let zone: route53.IHostedZone | undefined;
    let certificate: acm.ICertificate | undefined;
    if (props.dns) {
      zone = route53.HostedZone.fromHostedZoneAttributes(this, 'Zone', {
        hostedZoneId: props.dns.hostedZoneId,
        zoneName: props.dns.domain,
      });
      certificate = new acm.Certificate(this, 'SiteCert', {
        domainName: props.dns.domain,
        validation: acm.CertificateValidation.fromDns(zone),
      });
    }

    this.distribution = new cloudfront.Distribution(this, 'Cdn', {
      defaultBehavior: {
        origin: origins.S3BucketOrigin.withOriginAccessControl(bucket),
        viewerProtocolPolicy: cloudfront.ViewerProtocolPolicy.REDIRECT_TO_HTTPS,
        cachePolicy: cloudfront.CachePolicy.CACHING_OPTIMIZED,
        responseHeadersPolicy: cloudfront.ResponseHeadersPolicy.SECURITY_HEADERS,
        compress: true,
      },
      defaultRootObject: 'index.html',
      // Room links like /r/K7Q2XM are app routes, not files: serve the app.
      errorResponses: [
        { httpStatus: 403, responseHttpStatus: 200, responsePagePath: '/index.html', ttl: cdk.Duration.minutes(5) },
        { httpStatus: 404, responseHttpStatus: 200, responsePagePath: '/index.html', ttl: cdk.Duration.minutes(5) },
      ],
      minimumProtocolVersion: cloudfront.SecurityPolicyProtocol.TLS_V1_2_2021,
      httpVersion: cloudfront.HttpVersion.HTTP2_AND_3,
      domainNames: props.dns ? [props.dns.domain] : undefined,
      certificate,
    });

    if (zone && props.dns) {
      const target = route53.RecordTarget.fromAlias(new targets.CloudFrontTarget(this.distribution));
      new route53.ARecord(this, 'SiteA', { zone, recordName: props.dns.domain, target });
      new route53.AaaaRecord(this, 'SiteAAAA', { zone, recordName: props.dns.domain, target });
    }

    if (props.siteDir) {
      new s3deploy.BucketDeployment(this, 'DeploySite', {
        sources: [s3deploy.Source.asset(props.siteDir)],
        destinationBucket: bucket,
        distribution: this.distribution,
        distributionPaths: ['/index.html', '/sw.js', '/manifest.webmanifest'],
        prune: true,
      });
    }

    new cdk.CfnOutput(this, 'SiteUrl', {
      value: props.dns ? `https://${props.dns.domain}` : `https://${this.distribution.distributionDomainName}`,
    });
  }
}
