variable "name" { type = string }
resource "aws_vpc" "v" { cidr_block = "10.0.0.0/16" }
output "id" { value = aws_vpc.v.id }
output "obj" { value = { a = 1 } }
