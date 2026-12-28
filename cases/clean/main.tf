resource "aws_eip" "gate" {
  domain = "vpc"
}

output "address" {
  value = aws_eip.gate.public_ip
}
