import * as cdk from 'aws-cdk-lib';
import * as apigwv2 from 'aws-cdk-lib/aws-apigatewayv2';
import { WebSocketLambdaIntegration } from 'aws-cdk-lib/aws-apigatewayv2-integrations';
import * as acm from 'aws-cdk-lib/aws-certificatemanager';
import * as dynamodb from 'aws-cdk-lib/aws-dynamodb';
import * as lambda from 'aws-cdk-lib/aws-lambda';
import * as logs from 'aws-cdk-lib/aws-logs';
import * as route53 from 'aws-cdk-lib/aws-route53';
import * as targets from 'aws-cdk-lib/aws-route53-targets';
import { Construct } from 'constructs';
import { DnsConfig } from './config';

export interface GameStackProps extends cdk.StackProps {
  dns?: DnsConfig;
  stage: string;
  lambdaAsset: string;
}

/**
 * Online play: API Gateway WebSocket -> one Rust Lambda -> one DynamoDB table.
 * Everything is pay per use, so an idle game costs about nothing.
 */
export class GameStack extends cdk.Stack {
  public readonly wsUrl: string;

  constructor(scope: Construct, id: string, props: GameStackProps) {
    super(scope, id, props);

    // Items: ROOM#<code>/META and CONN#<id>/META. See crates/game-server/src/store.rs.
    const table = new dynamodb.TableV2(this, 'Table', {
      partitionKey: { name: 'pk', type: dynamodb.AttributeType.STRING },
      sortKey: { name: 'sk', type: dynamodb.AttributeType.STRING },
      billing: dynamodb.Billing.onDemand(),
      timeToLiveAttribute: 'expiresAt',
      // Rooms are short-lived game state, deleted by TTL after 24 h.
      pointInTimeRecoverySpecification: { pointInTimeRecoveryEnabled: false },
      removalPolicy: cdk.RemovalPolicy.RETAIN,
    });

    const fn = new lambda.Function(this, 'GameFn', {
      runtime: lambda.Runtime.PROVIDED_AL2023,
      architecture: lambda.Architecture.ARM_64,
      handler: 'bootstrap',
      code: lambda.Code.fromAsset(props.lambdaAsset),
      // Rust handler uses ~20-30 MB; 128 MB is the smallest size.
      memorySize: 128,
      // Each call is a few DynamoDB writes and posts, well under 1 s.
      timeout: cdk.Duration.seconds(10),
      environment: { TABLE_NAME: table.tableName },
      logGroup: new logs.LogGroup(this, 'GameFnLogs', {
        retention: logs.RetentionDays.TWO_WEEKS,
        removalPolicy: cdk.RemovalPolicy.DESTROY,
      }),
    });
    table.grantReadWriteData(fn);

    const api = new apigwv2.WebSocketApi(this, 'WsApi', {
      connectRouteOptions: { integration: new WebSocketLambdaIntegration('ConnectIntegration', fn) },
      disconnectRouteOptions: { integration: new WebSocketLambdaIntegration('DisconnectIntegration', fn) },
      defaultRouteOptions: { integration: new WebSocketLambdaIntegration('DefaultIntegration', fn) },
    });

    const stage = new apigwv2.WebSocketStage(this, 'Stage', {
      webSocketApi: api,
      stageName: props.stage,
      autoDeploy: true,
      // Bill cap. 1,000 games a day is ~0.7 messages/s on average.
      // 50/s is ~70x that. At most 50 x 86,400 x 30 = 130M messages/month.
      throttle: { rateLimit: 50, burstLimit: 100 },
    });
    api.grantManageConnections(fn);

    this.wsUrl = stage.url;
    if (props.dns) {
      const zone = route53.HostedZone.fromHostedZoneAttributes(this, 'Zone', {
        hostedZoneId: props.dns.hostedZoneId,
        zoneName: props.dns.domain,
      });
      const apiHost = `api.${props.dns.domain}`;
      const cert = new acm.Certificate(this, 'ApiCert', {
        domainName: apiHost,
        validation: acm.CertificateValidation.fromDns(zone),
      });
      const domainName = new apigwv2.DomainName(this, 'ApiDomain', { domainName: apiHost, certificate: cert });
      new apigwv2.ApiMapping(this, 'ApiMapping', { api, domainName, stage });
      new route53.ARecord(this, 'ApiA', {
        zone,
        recordName: apiHost,
        target: route53.RecordTarget.fromAlias(
          new targets.ApiGatewayv2DomainProperties(domainName.regionalDomainName, domainName.regionalHostedZoneId),
        ),
      });
      this.wsUrl = `wss://${apiHost}`;
    }

    new cdk.CfnOutput(this, 'WebSocketUrl', { value: this.wsUrl });
    new cdk.CfnOutput(this, 'TableName', { value: table.tableName });
  }
}
