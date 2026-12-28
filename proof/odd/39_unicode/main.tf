locals {
  größe   = "10.0.0.0/16"
}
resource "aws_vpc" "شبكة" {
  cidr_block = local.größe
  tags       = { "名前" = "é", ключ = 1 }
}
output "o" { value = aws_vpc.شبكة.id }
