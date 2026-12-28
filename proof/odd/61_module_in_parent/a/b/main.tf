module "c" { source = "../../c" }
output "v" { value = module.c.v }
