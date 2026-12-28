variable "names" { type = list(string) }
resource "aws_vpc" "a" {
  cidr_block = var.names [0]
}
output "x" { value = aws_vpc.a . id }
