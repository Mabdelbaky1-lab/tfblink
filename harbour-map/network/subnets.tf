resource "aws_subnet" "public" {
  count = length(var.zones)

  vpc_id                  = aws_vpc.harbour.id
  cidr_block              = cidrsubnet(aws_vpc.harbour.cidr_block, 8, count.index)
  availability_zone       = var.zones[count.index]
  map_public_ip_on_launch = true

  tags = {
    Name = "${var.name}-public-${count.index}"
  }
}

resource "aws_subnet" "private" {
  count = length(var.zones)

  vpc_id            = aws_vpc.harbour.id
  cidr_block        = cidrsubnet(aws_vpc.harbour.cidr_block, 8, count.index + 100)
  availability_zone = var.zones[count.index]

  tags = {
    Name = "${var.name}-private-${count.index}"
  }
}

output "public_subnet_ids" {
  value = aws_subnet.public[*].id
}

output "private_subnet_ids" {
  value = aws_subnet.private[*].id
}
