resource "aws_instance" "a" {
  ami           = "ami-1"
  instance_type = "t3.micro"
  lifecycle {
    ignore_changes = [
      ami, tags["Name"], tags.Env, root_block_device[0].volume_size,
      root_block_device.0.tags, user_data, tags_all,
    ]
  }
}
resource "aws_vpc" "b" {
  cidr_block = "10.0.0.0/16"
  lifecycle { ignore_changes = all }
}
resource "aws_vpc" "c" {
  cidr_block = "10.0.0.0/16"
  lifecycle { ignore_changes = ["tags"] }
}
