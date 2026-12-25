<?php declare(strict_types=1);

namespace TagCache\Exceptions;

/**
 * The server refused the request (HTTP 400, or a 2xx body of {"ok": false}), or the key was empty.
 * $errorCode is the server's reason, e.g. key_too_long, value_too_large, too_many_tags.
 */
final class InvalidRequestException extends ApiException
{
    public function __construct(public readonly string $errorCode, ?string $message = null, ?\Throwable $previous = null)
    {
        parent::__construct($message ?? $errorCode, 400, $previous);
    }
}
