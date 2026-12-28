resource "aws_vpc" "a" {
  cidr_block = "10.0.0.0/16"
  tags = {
    a = <<EOT
hi ${1 + 1}
EOT
  }
}
