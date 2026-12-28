variable "n" { type = number }
resource "aws_vpc" "v" { cidr_block = "10.0.0.0/16" }
output "n" { value = var.n }
output "v" { value = aws_vpc.v }
