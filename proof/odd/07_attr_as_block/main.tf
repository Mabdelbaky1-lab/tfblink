resource "aws_security_group" "a" {
  name    = "a"
  egress  = []
  ingress = [for p in [80, 443] : {
    description      = "p${p}"
    from_port        = p
    to_port          = p
    protocol         = "tcp"
    cidr_blocks      = ["10.0.0.0/8"]
    ipv6_cidr_blocks = []
    prefix_list_ids  = []
    security_groups  = []
    self             = false
  }]
}
