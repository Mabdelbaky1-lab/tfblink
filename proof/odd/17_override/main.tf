variable "size" { type = string }
resource "aws_instance" "a" {
  ami           = "ami-1"
  instance_type = var.size
  root_block_device { volume_size = 8 }
}
output "x" { value = "old" }
