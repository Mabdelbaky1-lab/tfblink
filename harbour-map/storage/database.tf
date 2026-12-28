resource "random_password" "database" {
  length  = 32
  special = false
}

resource "aws_db_subnet_group" "ships" {
  name       = var.name
  subnet_ids = var.subnet_ids
}

resource "aws_db_instance" "ships" {
  identifier              = "${var.name}-ships"
  engine                  = "postgres"
  engine_version          = "16"
  instance_class          = "db.t4g.medium"
  allocated_storage       = 40
  storage_encrypted       = true
  username                = "ships"
  password                = random_password.database.result
  db_subnet_group_name    = aws_db_subnet_group.ships.name
  backup_retention_period = 7
  skip_final_snapshot     = false
}
