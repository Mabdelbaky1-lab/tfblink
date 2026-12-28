ephemeral "random_password" "p" { length = 16 }
ephemeral "aws_secretsmanager_secret_version" "s" { secret_id = "x" }
variable "tok" {
  type      = string
  ephemeral = true
  nullable  = false
  sensitive = true
}
resource "aws_db_instance" "d" {
  instance_class      = "db.t3.micro"
  allocated_storage   = 10
  engine              = "postgres"
  username            = "u"
  password_wo         = ephemeral.random_password.p.result
  password_wo_version = 1
}
locals { j = jsondecode(ephemeral.aws_secretsmanager_secret_version.s.secret_string) }
output "o" {
  value     = var.tok
  ephemeral = true
}
