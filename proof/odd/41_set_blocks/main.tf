resource "aws_instance" "a" {
  ami           = "ami-1"
  instance_type = "t3.micro"
}
output "a" { value = [for d in aws_instance.a.ebs_block_device : d.volume_id] }
output "b" { value = tolist(aws_instance.a.ebs_block_device)[0].volume_id }
output "c" { value = one(aws_instance.a.ebs_block_device).volume_id }
output "d" { value = aws_instance.a.ebs_block_device.*.volume_id }
output "e" { value = { for d in aws_instance.a.ebs_block_device : d.device_name => d.volume_id } }
output "f" { value = element(aws_instance.a.*.id, 0) }
output "g" { value = lookup(aws_instance.a.tags, "x", "") }
