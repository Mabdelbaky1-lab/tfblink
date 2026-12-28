resource aws_vpc a {
  cidr_block = "10.0.0.0/16"
}
variable x { type = string }
output o { value = aws_vpc.a.id }
