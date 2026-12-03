# AWS Emulator (https://github.com/aws/aws-emulator), from the official Linux package.
# Recipe from https://docs.aws.amazon.com/emulator/latest/userguide/getting-started-docker.html
# The 0.0.0.0 bind is inside the container only; scripts/emulator.sh publishes on 127.0.0.1.
FROM public.ecr.aws/amazonlinux/amazonlinux:2023-minimal
ARG ARCH=x86_64
ADD https://downloads.aws.com/aws-emulator/packages/aws-emulator/LTS/latest/aws-emulator-${ARCH}.rpm /tmp/aws-emulator.rpm
RUN rpm -i /tmp/aws-emulator.rpm && rm /tmp/aws-emulator.rpm \
    && mkdir -p /home/emulator && chown 1000 /home/emulator
USER 1000
ENV HOME=/home/emulator EMULATOR_BIND_ADDRESS=0.0.0.0
ENTRYPOINT ["aws-emulator"]
