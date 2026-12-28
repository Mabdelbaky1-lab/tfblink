resource "aws_instance" "a" {
  root_block_device { volume_size = 16 }
  lifecycle { ignore_changes = [ami] }
}
output "x" { value = aws_instance.a.id }
