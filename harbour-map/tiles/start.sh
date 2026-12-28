#!/bin/sh
aws s3 sync "s3://${bucket}" /srv/tiles --region "${region}"
