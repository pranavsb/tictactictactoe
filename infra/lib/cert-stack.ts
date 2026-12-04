import * as cdk from 'aws-cdk-lib';
import * as acm from 'aws-cdk-lib/aws-certificatemanager';
import * as route53 from 'aws-cdk-lib/aws-route53';
import { Construct } from 'constructs';
import { DnsConfig } from './config';

export interface CertStackProps extends cdk.StackProps {
  dns: DnsConfig;
}

/**
 * The site's TLS certificate. The only thing that must live in us-east-1:
 * CloudFront accepts certificates from that region only.
 */
export class CertStack extends cdk.Stack {
  public readonly certificate: acm.ICertificate;

  constructor(scope: Construct, id: string, props: CertStackProps) {
    super(scope, id, props);
    const zone = route53.HostedZone.fromHostedZoneAttributes(this, 'Zone', {
      hostedZoneId: props.dns.hostedZoneId,
      zoneName: props.dns.domain,
    });
    this.certificate = new acm.Certificate(this, 'SiteCert', {
      domainName: props.dns.domain,
      validation: acm.CertificateValidation.fromDns(zone),
    });
  }
}
