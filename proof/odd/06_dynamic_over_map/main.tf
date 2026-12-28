variable "rules" {
  type = map(object({ port = number, cidrs = optional(list(string), ["10.0.0.0/8"]) }))
  default = { web = { port = 443 } }
}
resource "aws_security_group" "a" {
  name = "a"
  dynamic "ingress" {
    for_each = { for k, r in var.rules : k => r if r.port > 0 }
    iterator = rule
    content {
      description = rule.key
      from_port   = rule.value.port
      to_port     = rule.value["port"]
      protocol    = "tcp"
      cidr_blocks = rule.value.cidrs
    }
  }
}
