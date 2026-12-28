resource "aws_security_group" "a" {
  name    = "a"
  ingress = [{
    description      = null
    from_port        = "80"
    to_port          = 80
    protocol         = -1
    cidr_blocks      = null
    ipv6_cidr_blocks = null
    prefix_list_ids  = null
    security_groups  = null
    self             = "false"
  }]
}
