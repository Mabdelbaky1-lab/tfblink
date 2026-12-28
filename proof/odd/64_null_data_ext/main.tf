data "external" "e" { program = ["x"] }
data "terraform_remote_state" "r" {
  backend = "s3"
  config  = { bucket = "x", key = "k", region = "eu-central-1" }
}
resource "null_resource" "n" { triggers = { a = data.external.e.result.a } }
resource "aws_vpc" "v" { cidr_block = data.terraform_remote_state.r.outputs.vpc.cidr }
data "http" "ip" { url = "x" }
resource "aws_security_group_rule" "r" {
  type              = "ingress"
  from_port         = 0
  to_port           = 0
  protocol          = "-1"
  cidr_blocks       = ["${chomp(data.http.ip.response_body)}/32"]
  security_group_id = aws_security_group.g[0].id
}
resource "aws_security_group" "g" { count = "1" }
