resource "aws_instance" "a" {
  ami           = "ami-1"
  instance_type = "t3.micro"
  connection {
    host = coalesce(self.public_ip, self.private_ip)
    type = "ssh"
  }
  provisioner "remote-exec" {
    when       = create
    on_failure = continue
    inline     = ["echo ${self.root_block_device[0].volume_id}", "echo ${self.tags["Name"]}"]
    connection { host = self.ipv6_addresses[0] }
  }
}
