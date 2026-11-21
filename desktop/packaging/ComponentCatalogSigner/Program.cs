using System.Security.Cryptography;
using System.Text.Json;

if (args.Length != 4)
{
    Console.Error.WriteLine("usage: ComponentCatalogSigner <payload.json> <private-key.pem> <envelope.json> <public-key.txt>");
    return 2;
}

var payload = await File.ReadAllBytesAsync(args[0]);
var pem = await File.ReadAllTextAsync(args[1]);

using var key = ECDsa.Create();
key.ImportFromPem(pem);
var parameters = key.ExportParameters(false);
if (parameters.Curve.Oid.Value != ECCurve.NamedCurves.nistP256.Oid.Value
    || parameters.Q.X is null
    || parameters.Q.Y is null
    || parameters.Q.X.Length != 32
    || parameters.Q.Y.Length != 32)
{
    Console.Error.WriteLine("component catalog signing key must be ECDSA P-256");
    return 3;
}

var signature = key.SignData(
    payload,
    HashAlgorithmName.SHA256,
    DSASignatureFormat.IeeeP1363FixedFieldConcatenation);
if (!key.VerifyData(
        payload,
        signature,
        HashAlgorithmName.SHA256,
        DSASignatureFormat.IeeeP1363FixedFieldConcatenation))
{
    Console.Error.WriteLine("component catalog signature self-verification failed");
    return 4;
}

var publicKey = new byte[65];
publicKey[0] = 0x04;
Buffer.BlockCopy(parameters.Q.X, 0, publicKey, 1, 32);
Buffer.BlockCopy(parameters.Q.Y, 0, publicKey, 33, 32);

var envelope = new
{
    schema = 1,
    algorithm = "ecdsa-p256-sha256-p1363",
    payload = Convert.ToBase64String(payload),
    signature = Convert.ToBase64String(signature)
};

await File.WriteAllTextAsync(
    args[2],
    JsonSerializer.Serialize(envelope, new JsonSerializerOptions { WriteIndented = true }));
await File.WriteAllTextAsync(args[3], Convert.ToBase64String(publicKey));
return 0;
