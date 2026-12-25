<?php
/**
 * TagCache PHP SDK - quickstart. Needs a running server: php examples/basic.php
 *
 * @author Md. Aminul Islam Sarker <aminshamim@gmail.com>
 * @link https://github.com/aminshamim/tagcache
 */

require __DIR__ . '/../vendor/autoload.php';

use TagCache\Client;

$cache = Client::connect(
    getenv('TAGCACHE_URL') ?: 'http://127.0.0.1:8888',
    username: getenv('TAGCACHE_USERNAME') ?: 'admin',
    password: getenv('TAGCACHE_PASSWORD') ?: 'password',
);

$cache->set('example:user:42', '{"name":"Ada"}', tags: ['example:users'], ttl: 60);
var_dump($cache->get('example:user:42'));          // string '{"name":"Ada"}'
var_dump($cache->increment('example:visits'));     // int 1
var_dump($cache->invalidateTag('example:users'));  // int 1
var_dump($cache->get('example:user:42'));          // NULL
$cache->delete('example:visits');
