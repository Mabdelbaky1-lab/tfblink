resource "aws_lb" "l" {
  name            = "x"
  security_groups = toset(["a"])
  subnets         = [for s in aws_subnet.s : s.id]
  access_logs {
    bucket  = "x"
    enabled = "true"
  }
  idle_timeout = "60"
}
resource "aws_subnet" "s" {
  count      = length(local.c)
  vpc_id     = "x"
  cidr_block = local.c[count.index]
}
locals { c = cidrsubnets("10.0.0.0/16", [for i in range(3) : 8]...) }
output "a" { value = aws_lb.l.subnet_mapping.*.subnet_id }
output "b" { value = tolist(aws_lb.l.subnet_mapping)[0].subnet_id }
output "c" { value = aws_lb.l.access_logs[0]["bucket"] }
