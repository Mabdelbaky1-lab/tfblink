module "network" {
  source = "./network"
  name   = local.name
  zones  = var.zones
}

module "storage" {
  source     = "./storage"
  name       = local.name
  subnet_ids = module.network.private_subnet_ids
}

module "tiles" {
  source      = "./tiles"
  name        = local.name
  subnet_id   = module.network.private_subnet_ids[0]
  vpc_id      = module.network.vpc_id
  bucket_name = module.storage.tiles_bucket
}

module "web" {
  source     = "./web"
  name       = local.name
  domain     = var.domain
  vpc_id     = module.network.vpc_id
  subnet_ids = module.network.public_subnet_ids
  target_id  = module.tiles.instance_id
}

module "access" {
  source      = "./access"
  name        = local.name
  bucket_name = module.storage.tiles_bucket
}

module "alerts" {
  source = "git::https://git.example.org/modules/alerts.git?ref=v2.4.0"
  name   = local.name
  email  = "tide@example.org"
}
