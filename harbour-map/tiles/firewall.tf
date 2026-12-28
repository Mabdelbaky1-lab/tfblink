resource "aws_security_group" "tiles" {
  name_prefix = "${var.name}-tiles-"
  description = "Only the balancer may ask for tiles."
  vpc_id      = var.vpc_id
}

resource "aws_vpc_security_group_egress_rule" "out" {
  security_group_id = aws_security_group.tiles.id
  ip_protocol       = "-1"
  cidr_ipv4         = "0.0.0.0/0"
}
