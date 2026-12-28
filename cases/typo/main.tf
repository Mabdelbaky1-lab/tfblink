resource "aws_instance" "gate" {
  ami          = "ami-1"
  instance_typ = "t4g.small"
}
