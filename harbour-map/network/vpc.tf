variable "name" {
  type = string
}

variable "zones" {
  type = list(string)
}

resource "aws_vpc" "harbour" {
  cidr_block           = "10.40.0.0/16"
  enable_dns_hostnames = true

  tags = {
    Name = var.name
  }
}

resource "aws_internet_gateway" "harbour" {
  vpc_id = aws_vpc.harbour.id

  tags = {
    Name = var.name
  }
}

output "vpc_id" {
  value = aws_vpc.harbour.id
}
