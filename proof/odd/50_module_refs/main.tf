module "m" {
  source   = ".//m/"
  for_each = { a = 1, b = 2 }
  n        = each.value
}
module "c" {
  source = "./m"
  count  = 2
  n      = module.m[count.index == 0 ? "a" : "b"].n
}
output "a" { value = module.m["a"]["n"] }
output "b" { value = module.c[1].v.id }
output "c" { value = lookup(module.m, "a", null) }
output "d" { value = { for k, v in module.m : k => v if v.n > 0 } }
output "e" { value = merge([for m in module.c : { (m.n) = m.v }]...) }
output "f" { value = [for i, m in module.c : module.c[i].v.arn] }
output "g" { value = try(module.c[0].v.nope, module.c[5].n, 1) }
resource "aws_eip" "e" { depends_on = [module.m, module.c[0], aws_vpc.v, data.aws_region.r] }
resource "aws_vpc" "v" { cidr_block = "10.0.0.0/16" }
data "aws_region" "r" {}
